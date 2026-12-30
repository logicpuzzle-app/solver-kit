use super::*;
pub(in crate::solver) fn find(b: &Board<'_>) -> Result<Option<Deduction>, Conflict> {
    for k in 0..b.blocks.len() {
        let [a, c] = b.counts[k];
        if a == 0 || a != c {
            continue;
        }
        let complete = if let Some(n) = b.numbers[k] {
            a == n
        } else {
            [false, true].into_iter().any(|color| {
                !b.boundary(k)
                    .any(|(_, j, e)| b.walls[e].is_none() && b.p.gray()[j] == color)
            })
        };
        if !complete {
            continue;
        }
        let a = b.fixed_color(k, false);
        let c = b.fixed_color(k, true);
        if crate::board::orientations(b.p, &a)[0] != crate::board::orientations(b.p, &c)[0] {
            return Err(Conflict::Shape);
        }
        let marks: Vec<_> = b
            .boundary(k)
            .filter(|&(_, _, e)| b.walls[e].is_none())
            .map(|(_, _, e)| (e, true))
            .collect();
        if !marks.is_empty() {
            return Ok(Some(Deduction::new(
                "block_done",
                marks,
                b.blocks[k].clone(),
            )));
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn enclose_completed_block() {
    let p = super::fixtures::puzzle(4, 1, &[false, true, false, true], &[(0, 1)]);
    let b = Board::new(&p, &[Some(false), None, None]).unwrap();
    assert_eq!(find(&b).unwrap().unwrap().marks, vec![(1, true)]);
}
