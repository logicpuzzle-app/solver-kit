use super::*;
pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    for k in 0..b.blocks.len() {
        let Some(n) = b.numbers[k] else { continue };
        for color in [false, true] {
            let fixed = b.fixed_color(k, color);
            if fixed.is_empty() {
                continue;
            }
            if !budget.spend(b.p.len()) {
                return Ok(None);
            }
            let reachable = b.reach(k, color, &fixed[..1]);
            if reachable.len() < n {
                return Err(Conflict::Number);
            }
            if fixed.iter().any(|i| reachable.binary_search(i).is_err()) {
                return Err(Conflict::Partner);
            }
            if reachable.len() != n {
                continue;
            }
            // All reachable cells belong to the same canonical block.
            let mut marks = Vec::new();
            for &i in &reachable {
                for &(j, e) in &b.p.adjacent[i] {
                    if j > i && b.walls[e].is_none() && reachable.binary_search(&j).is_ok() {
                        marks.push((e, false));
                    }
                }
            }
            if !marks.is_empty() {
                return Ok(Some(Deduction::new("reach", marks, reachable)));
            }
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn exact_reachable_tile() {
    let p = super::fixtures::puzzle(4, 1, &[false, false, true, true], &[(0, 2)]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    assert_eq!(
        find(&b, &mut super::fixtures::budget())
            .unwrap()
            .unwrap()
            .marks,
        vec![(0, false)]
    );
}
