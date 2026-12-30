use super::*;
pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    for k in 0..b.blocks.len() {
        let [a, c] = b.counts[k];
        // A completed same-color component can constrain its partner even
        // without a number. Reach through only equal-color unseparated edges.
        for color in [false, true] {
            let fixed = b.fixed_color(k, color);
            if fixed.is_empty() {
                continue;
            }
            if !budget.spend(b.p.len()) {
                return Ok(None);
            }
            let region = b.reach(k, color, &fixed[..1]);
            if fixed.iter().any(|i| region.binary_search(i).is_err()) {
                return Err(Conflict::Partner);
            }
            let cap = region.len().min(b.numbers[k].unwrap_or(usize::MAX));
            if a > cap || c > cap {
                return Err(Conflict::Size);
            }
            if b.counts[k][!color as usize] != cap {
                continue;
            }
            let marks: Vec<_> = b
                .boundary(k)
                .filter(|&(_, j, e)| b.walls[e].is_none() && b.p.gray()[j] != color)
                .map(|(_, _, e)| (e, true))
                .collect();
            if !marks.is_empty() {
                return Ok(Some(Deduction::new(
                    "size_match",
                    marks,
                    b.blocks[k].clone(),
                )));
            }
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn closed_color_limits_other_color() {
    let p = super::fixtures::puzzle(4, 1, &[false, true, true, false], &[]);
    let b = Board::new(&p, &[Some(false), None, None]).unwrap();
    assert_eq!(
        find(&b, &mut super::fixtures::budget())
            .unwrap()
            .unwrap()
            .marks,
        vec![(1, true)]
    );
}
